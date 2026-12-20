"""Observe ordinary conditional portable caller proof and exact provider closure."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_text()).items()}
PUBLIC = PROTOCOL["provided_and_required_guarantee"]
PROVIDER = "portable_closure_provider"
PROFILE = "2.5.8.1.1"
SIGNATURE = "() -> I32"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"


def digest(path):
    """Identify an exact executable or fixture file."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def pinned(checkout, server):
    """Check the server binary and exact prerequisite source blobs."""
    assert digest(server) == PROTOCOL["server_sha256"]
    args = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only",
                                        PROTOCOL["server_source"], PROTOCOL["baseline"], "--", *args])
    sources = (CAPTURE, "draft/build/server/tests/mcp_e2e.py", "draft/build/server/tests/mcp_test_daemon.py",
               "draft/build/server/mcp_client.py", "draft/src/library/spg.rs",
               "draft/src/server/provider_admission.rs", "draft/src/server/verification_runs.rs")
    result = {}
    for path in sources:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == (checkout / path).read_bytes()
        result[path] = sha256(raw).hexdigest()
    library = (checkout / "draft/src/library/spg.rs").read_text()
    roster = library.split("pub const BUILD_TARGETS:", 1)[1].split("];", 1)[0]
    targets = re.findall(r'\("([a-z0-9_]+)", "([a-z-]+)"\)', roster)
    assert len(targets) == len(set(targets)) == 14
    sys.path.insert(0, str(checkout / "draft/build/server/tests"))
    return result, targets


def rule(name, predicate):
    """Declare one exact postcondition."""
    return {"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": predicate}]}


def function(name, body, contract):
    """Author a no-argument scalar function with an exact provided-contract reference."""
    return {"op": "put_function", "id": name, "signature": SIGNATURE,
            "canonical_body": body, "provided_contract": contract}


def interface(mcp, name, contract):
    """Bind an interface identifier to its public postcondition."""
    return {"op": "put_interface", "id": name + "_api", "name": name, "public_contract": mcp.local(contract)}


def bind(mcp, name, implementation, **scope):
    """Select one exact implementation with optional architecture and OS scope."""
    return {"op": "bind", "interface": mcp.local(name + "_api"), "implementation": mcp.local(implementation),
            "expected_implementation": None, **scope}


def apply(mcp, client, workspace, label, ops):
    """Use ordinary optimistic workspace editing."""
    return client.call("apply_change_set", mcp.apply_request(workspace["workspace_id"], workspace["revision"], label, ops))


def create(mcp, client, name):
    """Create an isolated fixture package under the maintained callable profile."""
    return client.call("create_package", {"name": name, "language_version": PROFILE})


def providers(mcp, client):
    """Publish all three genuinely verified provider variants through normal authoring."""
    result = {}
    for entry in PROTOCOL["cases"]:
        version = entry["version"]
        new = create(mcp, client, PROVIDER)
        seed = apply(mcp, client, new, "seed-provider", [
            {"op": "set_version", "version": version, "expected_version": None},
            rule("public", PUBLIC), rule("exact37", "result == 37"), rule("exact81", "result == 81"),
            function("default", BODIES["default"], mcp.local("exact37")),
            function("leaf", BODIES["override"], mcp.local("exact81")),
        ])
        pins = seed["identities"]
        delegate = entry["variant"] == "equal_result_through_local_leaf"
        ops = [interface(mcp, "variant", "public") | {"public_contract": pins["public"]},
               bind(mcp, "variant", "default") | {"implementation": pins["default"]}]
        if delegate:
            body = BODIES["delegation_template"].replace("{leaf}", pins["leaf"]).replace("{required}", pins["exact81"])
            ops.append(function("override", body, pins["exact81"]))
        target = bind(mcp, "variant", "override", arch="aarch64", os="macos")
        ops.append(target if delegate else target | {"implementation": pins["leaf"]})
        goals = apply(mcp, client, seed, "bind-provider", ops)
        review = client.call("verify_workspace", mcp.scope(goals))["report"]
        assert review["ok"] and review["report"]["status"] == "VERIFIED", review
        outcome = client.call("commit_workspace", mcp.scope(goals))
        path = Path(outcome["package_path"])
        result[version] = {"snapshot": outcome["snapshot_id"], "path": path,
                           "review": review["report"], "pins": pins | goals["identities"],
                           "delegated": delegate}
    return result


def call_result(mcp, catalog, body, version):
    """Author the exact consumer and separate local status from terminal admission."""
    workspace = create(mcp, catalog, "portable_closure_consumer")
    return apply(mcp, catalog, workspace, "bind-caller", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": PROVIDER, "version": version, "expected_version": None},
        rule("public", PUBLIC), function("probe", body, mcp.local("public")),
        interface(mcp, "probe", "public"), bind(mcp, "probe", "probe"),
    ])


def projection(provider, roster):
    """Independently resolve target scopes and evaluate the exact toy providers."""
    path = provider["path"]
    indexed = {row["implHash"]: row for row in json.loads((path / "functions.json").read_text())}
    bindings = json.loads((path / "bindings.json").read_text())
    interface = provider["pins"]["variant_api"]
    required = provider["pins"]["public"]
    scopes = {}
    for row in bindings:
        if row["interfaceHash"] == interface:
            scopes[(row.get("arch", ""), row.get("os", ""))] = row["implHash"]
    assert set(scopes) == {("", ""), ("aarch64", "macos")}
    expected_providers = {(value, required) for value in scopes.values()}
    review = provider["review"]
    verified = {
        (identity["implementation_hash"], identity["required_or_public_contract_hash"])
        for check in review["checks"] if check["body"] == check["refinement"] == "verified"
        if (identity := review["identities"][check["function"]])
    }
    assert expected_providers <= verified
    choices = []
    for arch, os_name in roster:
        scope = (arch, os_name) if (arch, os_name) in scopes else ("", "")
        impl = scopes[scope]
        body = indexed[impl]["canonicalBody"]
        direct = re.fullmatch(r"\{ return ([0-9]+)i32; \}", body)
        delegated = direct is None
        if delegated:
            leaf, contract = re.fullmatch(r'\{ return call\("([0-9a-f]{64})", "([0-9a-f]{64})"\); \}', body).groups()
            assert leaf == provider["pins"]["leaf"] and contract == provider["pins"]["exact81"]
            direct = re.fullmatch(r"\{ return ([0-9]+)i32; \}", indexed[leaf]["canonicalBody"])
        value = int(direct.group(1))
        assert value == (81 if scope != ("", "") else 37)
        assert delegated == (provider["delegated"] and scope != ("", ""))
        choices.append({"target": [arch, os_name], "binding_scope": list(scope), "implementation": impl,
                        "provided_contract": indexed[impl]["providedContractHash"], "actual_source": body,
                        "independent_value": value, "delegated": delegated})
    return {"provider_snapshot": provider["snapshot"], "interface": interface, "required_contract": required,
            "published_providers_verified": sorted(expected_providers), "selections": choices}


def inspect_run_rows(mcp, catalog, caller, run_ids):
    """Check exact ordinary run IDs and project their recorded obligations."""
    workspace_id = caller["workspace_id"]
    rows = []
    for run_id in run_ids:
        prefix = f"llmlang://workspace/{workspace_id}/object"
        run = mcp.read_object(catalog, f"{prefix}/verification_runs/{run_id}")["row"]
        obligation = mcp.read_object(catalog, f"{prefix}/verification_obligations/{run['obligation_hash']}")["row"]
        assert run["status"] == "VERIFIED" and obligation["caller_impl_hash"] == caller["identities"]["probe"]
        assert run["obligation_hash"] == obligation["obligation_hash"]
        rows.append(obligation)
    assert {row["kind"] for row in rows} == {"body_conformance", "public_refinement"}
    return sorted(rows, key=lambda row: row["kind"])


def consumer(mcp, client, directory, provider, version, succeeds):
    """Verify and publish through the ordinary gate, preserving rejected conditional details."""
    snapshot = client.call("import_package", {"path": str(provider["path"])})
    assert snapshot["snapshot_id"] == provider["snapshot"]
    caller_body = BODIES["qualified_caller"]
    assert caller_body == PROTOCOL["caller_input"]
    caller = call_result(mcp, client, caller_body, version)
    exact_scope = mcp.scope(caller)
    reply = client.call("verify_workspace", exact_scope, succeeds=succeeds)
    preview = reply if succeeds else reply["verification"]
    report = preview["report"]["report"]
    assert preview["report"]["ok"] == succeeds
    check, = report["checks"]
    assert check["body"] == check["refinement"] == "verified"
    committed = client.call("commit_workspace", exact_scope, succeeds=succeeds)
    if succeeds:
        assert report["status"] == report["scalar_status"] == "VERIFIED"
        records = inspect_run_rows(mcp, client, caller, preview["run_ids"])
        history = mcp.published_verification_runs(committed["package_path"])
        assert len(history) == 4 and all(run["status"] == "VERIFIED" for run, _ in history)
        assert {run["obligationHash"] for run, _ in history} == {row["obligation_hash"] for row in records}
        assert not any(row["kind"] == "call_compatibility" for _, row in history)
        outcome = {"terminal_status": report["status"], "publication": "published", "recorded": records,
                   "published_run_count": len(history), "snapshot": committed["snapshot_id"]}
    else:
        assert report["status"] == "REJECTED" and report["conditional_status"] == "VERIFIED"
        assert reply["code"] == "UnsupportedProfile" and not preview.get("run_ids")
        assert "leaf scalar signature" in reply["message"]
        assert committed["code"] == "UnsupportedProfile" and "snapshot_id" not in committed, committed
        assert not any(path.name == "portable_closure_consumer" for path in directory.rglob("portable_closure_consumer"))
        outcome = {"terminal_status": reply["code"], "publication": committed["code"],
                   "recorded": [], "published_run_count": 0}
    return {**outcome, "body": caller_body, "caller": caller["identities"]["probe"],
            "goal": caller["identities"]["public"],
            "local_status": report.get("conditional_status", report.get("scalar_status")),
            "local_roles": {role: check[role] for role in ("body", "refinement")},
            "local_query_sha256": report["boogie_source_sha256"]}


def execute(checkout, server, root, roster, queries):
    """Capture the separate queries in fresh catalogs and observe exact ordinary dispositions."""
    import mcp_e2e as mcp
    real_boogie = Path(os.environ["BOOGIE"]).resolve()
    z3 = Path(os.environ["Z3"]).resolve()
    captures = root / "capture"
    captures.mkdir()
    options = {"BOOGIE": str(checkout / CAPTURE), "LLMLANG_REAL_BOOGIE": str(real_boogie),
               "LLMLANG_BPL_CAPTURE": str(captures)}
    rows = {}
    try:
        with patch.dict(os.environ, options):
            with mcp.server(server, root / "provider") as client:
                published = providers(mcp, client)
            for entry in PROTOCOL["cases"]:
                version = entry["version"]
                directory = root / ("consumer-" + version)
                with mcp.server(server, directory) as client:
                    rows[version] = consumer(mcp, client, directory, published[version], version,
                                             succeeds=entry["expected_closure"] == "VERIFIED")
                rows[version]["provider"] = projection(published[version], roster)
    finally:
        mcp.shutdown_suite_daemons()
    hashes = {row["local_query_sha256"] for row in rows.values()}
    assert len(hashes) == 1
    (exact_hash,) = hashes
    query = captures / (exact_hash + ".bpl")
    assert digest(query) == exact_hash
    raw = query.read_text()
    assert "procedure required_body_interface_" in raw and "procedure body_portable_caller" in raw
    assert "result_value >= 0" in raw
    destination = queries / "conditional-caller.bpl"
    shutil.copyfile(query, destination)
    independent = subprocess.check_output([real_boogie, "/proverOpt:SOLVER=z3", f"/proverOpt:PROVER_PATH={z3}",
                                           "/trace", str(destination)], text=True)
    verified = re.search(r"finished with ([0-9]+) verified, 0 errors", independent)
    assert verified and int(verified.group(1)) == 2, independent
    assert len({row["goal"] for row in rows.values()}) == len({row["caller"] for row in rows.values()}) == 1
    assert rows["1"]["recorded"] != rows["3"]["recorded"]
    assert rows["2"]["terminal_status"] == "UnsupportedProfile"
    assert all(row["local_status"] == "VERIFIED" for row in rows.values())
    return rows, {"proof_checks_verified": int(verified.group(1)), "query_sha256": exact_hash,
                  "boogie_image_sha256": digest(real_boogie), "z3_image_sha256": digest(z3)}


def main():
    """Pin all input provenance and save exact observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--checkout", default=Path.cwd(), type=Path)
    parser.add_argument("--queries", required=True, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    server = args.server.resolve()
    hashes, targets = pinned(root, server)
    args.queries.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-portable-premise-") as directory:
        rows, query = execute(root, server, Path(directory), targets, args.queries)
    print(json.dumps({"baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
                      "input_sha256": hashes, "runner_sha256": digest(Path(__file__)), "versions": rows,
                      "conditional_query": query, "independently_checked_targets": len(targets),
                      "python": sys.version.split()[0]}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
