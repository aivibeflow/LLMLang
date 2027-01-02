"""Replay revision-bound provider selection through the real MCP Toolchain."""

import argparse
import ctypes
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
TESTS = "draft/build/server/tests"
TARGET = ("x86_64", "linux")
AXIS = (("x86_64", "linux"), ("x86_64", ""), ("", "linux"), ("", ""))
NAME = "provider_revision"
QUALIFIED = NAME + ".get"
VALUES = {"fallback": 41, "arch": 42, "os": 43, "exact": 44, "new_fallback": 46}
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TOOLS = ("draft/build/server/mcp_client.py", "draft/build/server/run_timing.py",
         f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py")
BUILD_INPUTS = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml",
                "draft/build/server/Cargo.lock")


def sha(path):
    """Identify the actual artifact or maintained tool input."""
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def local(label):
    """Reference an object authored within the same change set."""
    return {"local": label}


def contract(label, predicate):
    """Describe an explicit scalar postcondition."""
    return {"op": "put_contract", "id": label, "rules": [{"kind": "ensures", "predicate": predicate}]}


def provider(label, value):
    """Introduce a provider with its own exact scalar result contract."""
    return [contract(label + "_contract", f"result == {value}"),
            {"op": "put_function", "id": label, "signature": "() -> I32",
             "canonical_body": f"{{ return {value}i32; }}", "provided_contract": local(label + "_contract")}]


def interface(label, limit, *, export=False):
    """Introduce an immutable public revision and its ordinary native export."""
    operations = [contract(label + "_contract", f"result >= {limit}"),
                  {"op": "put_interface", "id": label, "name": QUALIFIED,
                   "public_contract": local(label + "_contract")}]
    if export:
        operations.append({"op": "put_export", "interface": local(label),
                           "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_provider_revision_get"}})
    return operations


def bind(api, implementation, axis, expected=None):
    """Express an optimistic edit on one named target binding row."""
    return {"op": "bind", "interface": api, "implementation": implementation,
            "arch": axis[0], "os": axis[1], "expected_implementation": expected}


def query(client, scope, *, succeeds=True):
    """Request the public matches from anchored parameter discovery."""
    result = client.call("find_functions_by_parameter_types", {"scope": scope, "parameters": [],
                         "target": "linux-x86_64"}, succeeds=succeeds)
    if not succeeds:
        return result
    matches = [entry for entry in result["matches"] if entry.get("interface_name") == QUALIFIED]
    return matches


def reference(client, inspect_scope, discovery_scope, version, limit, ids, expected_api):
    """Enumerate the active authoritative binding table independently of native resolution."""
    raw = client.call("inspect_spg", inspect_scope)
    tables = raw["tables"]
    assert raw["version"] == version
    identity = {ids[label]: (label, value) for label, value in VALUES.items()}
    eligible = []
    assert len({row["versionHash"] for row in tables["bindings"].values()}) == 1
    for row in tables["bindings"].values():
        assert row["interfaceHash"] == expected_api
        axes = row["arch"], row["os"]
        if any(value and value != target for value, target in zip(axes, TARGET, strict=True)):
            continue
        impl = row["implHash"]
        label, value = identity[impl]
        function = tables["functions"][impl]
        assert function["providedContractHash"] == ids[label + "_contract"]
        assert function["canonicalBody"] == f"{{ return {value}i32; }}"
        eligible.append({"axes": list(axes), "specificity": sum(map(bool, axes)), "impl": impl,
                         "value": value, "refines_public": value >= limit})
    assert eligible and len({tuple(row["axes"]) for row in eligible}) == len(eligible)
    best = [row for row in eligible if row["specificity"] == max(r["specificity"] for r in eligible)]
    observed = query(client, discovery_scope)
    public = tables["interfaces"][expected_api]["publicContractHash"]
    assert public == ids["api_old_contract" if version == "1" else "api_new_contract"]
    if len(best) > 1:
        assert not observed
        disposition = "ambiguous"
    else:
        assert len(observed) == 1
        match = observed[0]
        assert (match["impl_hash"], match["contract_hash"], match["binding_version"]) == (
            best[0]["impl"], public, version)
        disposition = "compatible" if best[0]["refines_public"] else "incompatible"
    return {"version": version, "public_contract": public, "interface": expected_api, "lower_bound": limit,
            "disposition": disposition, "ranked_table": sorted(eligible, key=lambda row: row["axes"]),
            "discoverable": [row["impl_hash"] for row in observed],
            "highest_priority": sorted(row["impl"] for row in best)}


def current(client, workspace, version, limit, ids, api):
    """Read an active draft without collapsing scope into retained-snapshot semantics."""
    from mcp_e2e import scope
    return reference(client, {"workspace_id": workspace["workspace_id"]}, scope(workspace),
                     version, limit, ids, ids[api])


def build(client, snapshot, expected, *, succeeds=True):
    """Check an exact snapshot's ordinary native-link diagnostic or public C result."""
    result = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                         "artifact_kind": "c_shared"}, succeeds=succeeds)
    if not succeeds:
        assert result["code"] == "AmbiguousBinding"
        assert '("x86_64", "")' in result["message"] and '("", "linux")' in result["message"]
        return result
    artifact = Path(result["artifact"])
    invoke = ctypes.CDLL(str(artifact)).llmlang_c_provider_revision_get
    invoke.argtypes = []
    invoke.restype = ctypes.c_int32
    actual = invoke()
    assert actual == expected
    return {"snapshot_id": snapshot, "returned": actual, "shared_artifact_sha256": sha(artifact),
            "artifact_bytes": artifact.stat().st_size}


def run(client, writer):
    """Observe stale edits, overlapping partials, failed refinement and exact rebinding."""
    from mcp_e2e import apply_request, scope

    def author(who, workspace, label, operations, *, succeeds=True):
        """Apply one compare-and-set change set through the normal endpoint."""
        return who.call("apply_change_set",
                        apply_request(workspace["workspace_id"], workspace["revision"], label, operations),
                        succeeds=succeeds)

    base = client.call("create_package", {"name": NAME, "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        *(op for label, value in VALUES.items() for op in provider(label, value)),
        *interface("api_old", 40, export=True),
        bind(local("api_old"), local("fallback"), AXIS[3]), bind(local("api_old"), local("arch"), AXIS[1]),
    ]
    base = author(client, base, "initial", operations)
    ids = dict(base["identities"])
    old = client.call("commit_workspace", scope(base))
    draft = client.call("open_workspace", {"snapshot_id": old["snapshot_id"]})
    before = current(client, draft, "1", 40, ids, "api_old")
    assert before["disposition"] == "compatible" and before["discoverable"] == [ids["arch"]]

    changed = author(writer, draft, "edit", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        *interface("api_new", 42, export=True),
        bind(local("api_new"), ids["new_fallback"], AXIS[3], ids["fallback"]),
        bind(local("api_new"), ids["arch"], AXIS[1], ids["arch"]),
        bind(local("api_new"), ids["os"], AXIS[2]),
    ])
    ids.update(changed["identities"])
    active = current(client, changed, "2", 42, ids, "api_new")
    assert active["disposition"] == "ambiguous"
    assert sorted(active["highest_priority"]) == sorted([ids["arch"], ids["os"]])
    # The old exact candidate still refines the new contract, so a candidate-only recheck cannot identify the tie.
    assert any(row["impl"] == before["discoverable"][0] and row["refines_public"] for row in active["ranked_table"])

    stale = query(client, scope(draft), succeeds=False)
    staged = bind(ids["api_old"], before["discoverable"][0], AXIS[1], ids["arch"])
    stale_bind = author(client, draft, "stale-bind", [staged], succeeds=False)
    assert {stale["code"], stale_bind["code"]} == {"StaleRevision"}
    assert stale["message"] == stale_bind["message"] == f"current revision is {changed['revision']}"
    assert current(client, changed, "2", 42, ids, "api_new") == active

    ambiguous = client.call("commit_workspace", scope(changed))
    ambiguous_build = build(client, ambiguous["snapshot_id"], None, succeeds=False)
    third = client.call("open_workspace", {"snapshot_id": ambiguous["snapshot_id"]})
    bad = author(writer, third, "bad-exact", [
        {"op": "set_version", "version": "3", "expected_version": "2"},
        bind(ids["api_new"], ids["fallback"], AXIS[0]),
    ])
    provisional = current(client, bad, "3", 42, ids, "api_new")
    assert provisional["disposition"] == "incompatible" and provisional["discoverable"] == [ids["fallback"]]
    refusal = client.call("commit_workspace", scope(bad), succeeds=False)
    assert refusal["code"] == "VerificationFailed"
    failures = [row for row in refusal["verification"]["failures"] if row["kind"] == "provider-guarantee"]
    assert len(failures) == 1, refusal["verification"]["failures"]
    failure, = failures
    assert failure["function"]["impl_hash"] == ids["fallback"]
    assert failure["contract"]["contract_hash"] == ids["api_new_contract"]
    assert failure["comparison_contract"]["contract_hash"] == ids["fallback_contract"]
    witness = failure["evidence"]
    assert witness["status"] == "confirmed-source"
    assert witness["model_outcome"] == witness["observed_outcome"] == {"error": None, "value": 41}
    observed_bad = {"code": refusal["code"], "message": refusal["message"], "kind": failure["kind"],
                    "provided": failure["comparison_contract"]["contract_hash"],
                    "public": failure["contract"]["contract_hash"], "impl": ids["fallback"],
                    "witness": witness}
    uncommitted = client.call("inspect_workspace", {"workspace_id": bad["workspace_id"]})
    assert uncommitted["revision"] == bad["revision"] and uncommitted["state"] == "open"
    stale_pin = author(client, bad, "stale-row", [bind(ids["api_new"], ids["exact"], AXIS[0])], succeeds=False)
    assert stale_pin["code"] == "Conflict", stale_pin
    assert current(client, bad, "3", 42, ids, "api_new") == provisional

    good = author(client, bad, "fresh-exact", [bind(ids["api_new"], ids["exact"], AXIS[0], ids["fallback"])])
    final = current(client, good, "3", 42, ids, "api_new")
    assert final["disposition"] == "compatible" and final["discoverable"] == [ids["exact"]]
    released = client.call("commit_workspace", scope(good))
    pinned_old = {"snapshot_id": old["snapshot_id"]}
    assert reference(client, pinned_old, pinned_old, "1", 40, ids, ids["api_old"]) == before
    pinned_final = {"snapshot_id": released["snapshot_id"]}
    assert reference(client, pinned_final, pinned_final, "3", 42, ids, ids["api_new"]) == final
    native = [build(client, old["snapshot_id"], VALUES["arch"]), build(client, released["snapshot_id"], VALUES["exact"])]
    return {"baseline_selection": before, "after_contract_edit": active, "provisional_exact": provisional,
            "rebound": final, "stale_discovery": stale, "stale_authoring": stale_bind,
            "stale_row": stale_pin, "ambiguous_build": ambiguous_build, "incompatible_publication": observed_bad,
            "published_snapshots": [old["snapshot_id"], ambiguous["snapshot_id"], released["snapshot_id"]],
            "revision_schedule": [draft["revision"], changed["revision"], third["revision"], bad["revision"],
                                  good["revision"]], "native": native}


def main():
    """Bind the cached server to its sources and use ordinary streamable HTTP clients."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "scratch"):
        parser.add_argument(name, type=lambda text: Path(text).resolve(strict=True))
    args = parser.parse_args()
    protocol = json.loads((HERE / "protocol.json").read_bytes())
    assert sha(args.server) == SERVER_SHA256
    for pair in [(protocol["server_source"], protocol["baseline"], *BUILD_INPUTS),
                 (protocol["baseline"], "--", *TOOLS)]:
        assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", *pair])
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    verifier_tools = {name: sha(Path(os.environ[name])) for name in ("BOOGIE", "Z3")}
    native_tools = {name: sha(Path(which(name))) for name in ("rustc", "cc")}
    with TemporaryDirectory(prefix="provider-", dir=args.scratch) as directory:
        root = Path(directory)
        os.environ["TMPDIR"] = directory
        try:
            with server(args.server, root / "catalog") as client, server(args.server, root / "catalog") as writer:
                result = run(client, writer)
                catalog_bytes = sum(path.stat().st_size for path in root.rglob("*") if path.is_file())
                assert catalog_bytes < 12 * 1024**2
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"protocol": sha(HERE / "protocol.json"), "checker": sha(Path(__file__)),
                      "baseline": protocol["baseline"], "server_build_source": protocol["server_source"],
                      "tools": {name: sha(args.checkout / name) for name in TOOLS},
                      "server_sha256": sha(args.server), "python": platform.python_version(), "host_arch": platform.machine(),
                      "legacy_verifiers_sha256": verifier_tools, "native_tools_sha256": native_tools, **result}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
