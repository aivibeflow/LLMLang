"""Recover ordinary explicitly revised caller bindings on the RT-24 structural histories."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import re
from shutil import copytree, rmtree
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
PIN = PLAN["baseline"]
RT24 = Path("research/toolchain-and-collaboration/RT-24")
PRIOR = RT24 / "ORDINARY-STRUCTURAL-HISTORIES-01/check.py"
PREVIOUS_RECOVERY = RT24 / "SNAPSHOT-MAPPING-RECOVERY-01/evidence.json"
TARGET = "linux-x86_64"
CASE_PAIRS = {"split": ("initial", "split"), "merge": ("merge_before", "merge")}
BODY = json.loads((HERE / "bodies.json").read_text())


def git(checkout, *args):
    return subprocess.check_output(["git", "-C", checkout, *args])


def load(checkout, executable):
    for artifact in (PRIOR, PREVIOUS_RECOVERY):
        assert git(checkout, "show", f"{PIN}:{artifact}") == (checkout / artifact).read_bytes()
    scopes = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    assert not git(checkout, "diff", "--name-only", PLAN["server_source"], PIN, "--", *scopes)
    assert not git(checkout, "diff", "--name-only", PIN, "--", *scopes)
    assert sha256(executable.read_bytes()).hexdigest() == PLAN["server_sha256"]
    located = importlib.util.spec_from_file_location("ordinary_structural_preserved", checkout / PRIOR)
    prior = importlib.util.module_from_spec(located)
    located.loader.exec_module(prior)
    fixture, ordinary, inputs, _ = prior.pinned_inputs(checkout, executable, checkout / PREVIOUS_RECOVERY)
    inputs[str(PRIOR)] = sha256((checkout / PRIOR).read_bytes()).hexdigest()
    return prior, fixture, ordinary, inputs


def implementation(mcp, name, target, required, form):
    content = BODY[form]["canonicalBody"].replace("CALLEE", target).replace("REQUIRED", required)
    return {**mcp.implementation(name, mcp.constant(0), required), "canonical_body": content}


def define_export(interface, symbol):
    return {"op": "put_export", "interface": interface,
            "declaration": {"abi": "linux-x86_64-sysv", "symbol": symbol}}


def declarations(package_path):
    root = Path(package_path)
    return {
        "functions": {item["implHash"]: item for item in json.loads((root / "functions.json").read_text())},
        "interfaces": {item["interfaceHash"]: item for item in json.loads((root / "interfaces.json").read_text())},
        "rules": json.loads((root / "contract_rules.json").read_text()),
        "bindings": json.loads((root / "bindings.json").read_text()),
        "obligations": json.loads((root / "verification_obligations.json").read_text()),
        "runs": json.loads((root / "verification_runs.json").read_text()),
        "versions": json.loads((root / "versions.json").read_text()),
    }


def literal(body):
    result = re.fullmatch(r"\{ return (\d+); \}", body)
    assert result, body
    return int(result[1])


def exact_requirement(data, key):
    rows = [row["predicate"]["expression"] for row in data["rules"]
            if row["contractHash"] == key and row["kind"] == "ensures"]
    predicate, = rows
    match = re.fullmatch(r"result == (\d+)", predicate)
    assert match, predicate
    return int(match[1])


def foreign_interface(data, version, caller):
    version_key, = [row["versionHash"] for row in data["versions"] if row["version"] == version]
    interface, = [row["interfaceHash"] for row in data["bindings"]
                  if row["versionHash"] == version_key and row["implHash"] == caller]
    return interface


def expected_existing(data, package, edges):
    choices = {}
    for caller, edge in edges.items():
        interface = foreign_interface(data, package["version"], caller)
        value = exact_requirement(data, edge["required_contract_hash"])
        assert value == literal(data["functions"][edge["callee"]]["canonicalBody"])
        symbol = f"prior_{value}"
        choices[symbol] = {"edge": edge, "interface": interface, "required_literal": value}
    return choices


def checked_snapshot(prior, client, packet, caller_ids, descriptors):
    """Recover graph, typed bodies and public bindings from separate normal views."""
    view = prior.inspect(client, packet, caller_ids)
    data = declarations(packet["package_path"])
    outputs = {}
    for name, observation in descriptors.items():
        edge = view["callers"][observation["edge"]["caller"]]
        assert edge == observation["edge"]
        selected = foreign_interface(data, view["version"], edge["caller"])
        assert selected == observation["interface"]
        guaranteed = exact_requirement(data, edge["required_contract_hash"])
        assert guaranteed == literal(data["functions"][edge["callee"]]["canonicalBody"])
        assert guaranteed == observation["required_literal"]
        body = data["functions"][edge["caller"]]["canonicalBody"]
        target, required = edge["callee"], edge["required_contract_hash"]
        quoted = re.escape(f'call("{target}", "{required}")')
        assert re.fullmatch(r"\{ (return " + quoted + r";|let observed = " + quoted
                            + r"; return observed;) \}", body), body
        obligation, = [row for row in data["obligations"]
                       if row["kind"] == "call_compatibility" and row["callerImplHash"] == edge["caller"]
                       and row["calleeImplHash"] == target and row["callerRequiredContractHash"] == required]
        statuses = {row["status"] for row in data["runs"] if row["obligationHash"] == obligation["obligationHash"]}
        assert statuses == {"VERIFIED"}, (name, statuses)

        outputs[name] = {
            "edge": edge, "interface": selected, "public_contract": data["interfaces"][selected]["publicContractHash"],
            "required_literal": guaranteed, "callee_literal": literal(data["functions"][edge["callee"]]["canonicalBody"]),
            "caller_body": body, "compatibility_obligation": obligation, "stored_status": sorted(statuses),
        }
    return view | {"explicit_caller_bindings": outputs}


def bindings_for_successor(prior, ordinary, client, group, packet, previous):
    """Explicitly author caller decisions for the exact current target providers."""
    mcp = ordinary.mcp
    data = declarations(packet["package_path"])
    prior_descriptors = expected_existing(data, packet, previous["callers"])
    operations = []
    plans = []
    if group == "split":
        choice = (("public_legacy", "legacy", "direct"), ("public_modern", "modern", "local"))
    else:
        choice = (("public_joined", "left", "direct"), ("public_joined", "right", "local"))
    for address, role, form in choice:
        provider = previous["selected"][address]["implementation"]
        required = data["functions"][provider]["providedContractHash"]
        value = exact_requirement(data, required)
        assert value == literal(data["functions"][provider]["canonicalBody"])
        caller, interface = f"migrated_{role}", f"interface_{role}"
        symbol = caller
        operations.extend([
            implementation(mcp, caller, provider, required, form),
            {"op": "put_interface", "id": interface, "name": caller, "public_contract": required},
            {"op": "bind", "interface": mcp.local(interface), "implementation": mcp.local(caller),
             "expected_implementation": None},
        ])
        plans.append((caller, interface, symbol, provider, required, value))

    refusal = None
    if group == "split":
        old, = prior_descriptors.values()
        caller, _, _, provider, need, value = plans[0]
        same_obligation = prior.extend(ordinary, client, packet, "8.2.0", "strict-old-public-contract", [
            implementation(mcp, caller, provider, need, "direct"),
            {"op": "bind", "interface": old["interface"], "implementation": mcp.local(caller),
             "expected_implementation": old["edge"]["caller"]},
            {"op": "set_entry_point", "implementation": mcp.local(caller),
             "expected_implementation": old["edge"]["caller"]},
        ])
        outcome = client.call("commit_workspace", mcp.scope(same_obligation), succeeds=False)
        assert outcome["code"] == "VerificationFailed"
        failures = outcome["verification"]["failures"]
        failure, = [row for row in failures if row["contract"]["contract_hash"] == old["edge"]["required_contract_hash"]]
        assert failure["function"]["impl_hash"] == same_obligation["identities"][caller]
        assert failure["comparison_contract"]["contract_hash"] == need
        refusal = {"code": outcome["code"], "failure_kind": failure["kind"],
                   "old_public": old["edge"]["required_contract_hash"], "old_literal": old["required_literal"],
                   "new_provided": need, "new_literal": value, "target": provider}

    legacy_interface = next(iter(prior_descriptors.values()))["interface"]
    workspace = client.call("open_workspace", {"snapshot_id": packet["snapshot_id"]})
    request = mcp.apply_request(workspace["workspace_id"], workspace["revision"], "unsupported-c-export",
                                [define_export(legacy_interface, "llmlang_c_refused")])
    rejected = client.call("apply_change_set", request, succeeds=False)
    assert rejected["code"] == "ValidationFailed"
    assert "C exports require an edition with native C ABI declarations" in rejected["message"]
    unchanged = ordinary.apply(client, workspace, "revision-after-c-refusal", [
        {"op": "set_version", "version": "8.3.0", "expected_version": packet["version"]}])
    c_refusal = {"code": rejected["code"], "message": rejected["message"],
                 "original_revision_still_accepted": unchanged["revision"] != workspace["revision"]}

    named_version = {"split": "2.2.0", "merge": "3.1.0"}[group]
    changed = prior.extend(ordinary, client, packet, named_version, f"{group}-explicit-caller-decisions", operations)
    successor, status = ordinary.publish(client, changed)
    assert status == "VERIFIED"
    ids = changed["identities"]
    migrated = {}
    for caller, interface, symbol, provider, required, value in plans:
        edge = {"caller": ids[caller], "callee": provider, "required_contract_hash": required}
        migrated[symbol] = {"edge": edge, "interface": ids[interface], "required_literal": value}
    assert len({item["edge"]["caller"] for item in migrated.values()}) == 2
    descriptors = {**prior_descriptors, **migrated}
    result = checked_snapshot(prior, client, successor, [row["edge"]["caller"] for row in descriptors.values()], descriptors)
    assert previous["selected"] == result["selected"]
    assert previous["callers"].items() <= result["callers"].items()
    assert all(result["explicit_caller_bindings"][k]["public_contract"] == v["edge"]["required_contract_hash"]
               for k, v in migrated.items())
    readback = prior.inspect(client, packet, previous["callers"])
    assert readback == previous
    return successor, status, result, descriptors, refusal, c_refusal


def tree_history(fixture, repo, package_rows):
    """Store each exact package and logical decision as distinct ordinary Git bytes."""
    repo.mkdir()
    fixture.git(repo, "init", "--quiet", "-b", "main", "--object-format=sha1")
    recorded, parent = [], None
    for label, package, status, selected, exports in package_rows:
        source = Path(package["package_path"])
        payload = repo / fixture.PAYLOAD
        if payload.exists():
            rmtree(payload)
        copytree(source, payload)
        (repo / fixture.MAPPING).write_text(json.dumps(selected, indent=2, sort_keys=True) + "\n")
        fixture.git(repo, "read-tree", "--empty")
        tree = fixture.commit(repo, label)
        assert fixture.inventory(payload) == fixture.inventory(source)
        if parent is not None:
            assert fixture.git_text(repo, "rev-parse", f"{tree['commit']}^") == parent
        recorded.append({"generation": tree, "parent": parent, "mapping": selected,
                         "files": fixture.inventory(source), "descriptors": exports, "verification": status})
        parent = tree["commit"]
    return recorded


def native(client, packet):
    """Try normal exact-package native build routes without changing the historical package."""
    observations = {}
    for kind in ("default", "c_shared"):
        observations[kind] = {}
        for level in (0, 3):
            args = {"snapshot_id": packet["snapshot_id"], "target": TARGET, "optimize": level == 3}
            if kind == "c_shared":
                args["artifact_kind"] = kind
                result = client.call("build_package", args, succeeds=False)
                assert result["code"] == "InvalidArguments"
                assert result["message"] == "package has no selected C exports"
            else:
                result = client.call("build_package", args, succeeds=False)
                assert result["code"] == "InvalidArguments", result
                assert result["message"] == "expected ordinary main with an ADR-032 signature", result
            observations[kind][str(level)] = {"code": result["code"], "message": result["message"]}
    return observations


def restore(prior, fixture, ordinary, executable, scratch, histories):
    """Cold-import every selected Git package after retirement of the producer."""
    checked = []
    for group, rows in histories.items():
        for row in rows:
            with TemporaryDirectory(prefix="consumer-", dir=scratch) as temporary:
                fresh = Path(temporary)
                clone, catalog = (fresh / name for name in ("clone", "catalog"))
                fixture.git(scratch, "clone", "--quiet", "--no-local", str(scratch / group), str(clone))
                assert fixture.verify_tree(clone, row["generation"]) == row["files"]
                mapping = json.loads((clone / fixture.MAPPING).read_text())
                assert mapping == row["mapping"]
                try:
                    with ordinary.mcp.server(executable, catalog) as client:
                        packet = client.call("import_package", {"path": str(clone / fixture.PAYLOAD)})
                        assert packet["verification_status"] == "unchecked"
                        reopened = packet | {"package_path": str(clone / fixture.PAYLOAD)}
                        if row["descriptors"]:
                            actual = checked_snapshot(prior, client, reopened, mapping["callers"], row["descriptors"])
                            row["native"] = native(client, reopened)
                        else:
                            actual = prior.inspect(client, reopened, mapping["callers"])
                        assert actual == mapping
                finally:
                    ordinary.mcp.stop_suite_daemon(catalog)
                row["recovered"] = actual
                row["import_verification"] = packet["verification_status"]
                checked.append(row)
    pairs = [[left["mapping"] == right["recovered"] for right in checked] for left in checked]
    assert all(answer == (i == j) for i, row in enumerate(pairs) for j, answer in enumerate(row))
    return pairs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    executable = args.server.resolve(strict=True)
    prior, fixture, ordinary, inputs = load(args.checkout.resolve(strict=True), executable)
    histories, refusals, c_refusals = {}, {}, {}
    with TemporaryDirectory(prefix="llmlang-structural-caller-") as temporary:
        scratch = Path(temporary)
        os.environ["TMPDIR"] = str(scratch)
        try:
            with TemporaryDirectory(prefix="producer-", dir=scratch) as producer:
                catalog = Path(producer) / "author"
                try:
                    published, views, failures, _, public_schema = prior.author(ordinary, executable, catalog)
                    with ordinary.mcp.server(executable, catalog) as client:
                        for group, (before, after) in CASE_PAIRS.items():
                            candidate = bindings_for_successor(prior, ordinary, client, group, published[after][0], views[after])
                            item, status, observed, exports, refusal, c_refusal = candidate
                            c_refusals[group] = c_refusal
                            rows = [(label, published[label][0], published[label][1], views[label], {})
                                    for label in (before, after)]
                            histories[group] = tree_history(fixture, scratch / group, rows + [
                                (f"{group}_explicit", item, status, observed, exports),
                            ])
                            if refusal:
                                refusals[group] = refusal
                finally:
                    ordinary.mcp.stop_suite_daemon(catalog)
            assert not catalog.exists()
            paired = restore(prior, fixture, ordinary, executable, scratch, histories)
        finally:
            ordinary.mcp.shutdown_suite_daemons()
    print(json.dumps({
        "baseline": PIN, "histories": histories, "old_caller_refusals": failures,
        "strict_public_refinement": refusals, "legacy_c_export_refusals": c_refusals, "crossed_mapping_matrix": paired, "inputs": inputs,
        "producer_removed_before_recovery": True, "public_commit_schema": public_schema,
        "server_sha256": PLAN["server_sha256"], "git": fixture.git_text(args.checkout, "--version"),
        "python": sys.version.split()[0],
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
