"""Check recursive and external call coverage with exact source and graph evidence."""

import argparse
from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MCP = ROOT / "draft/build/server/tests"
SPG = ROOT / "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
sys.path[:0] = [str(MCP), str(SPG)]
from c_callback_target import check_c_callbacks, check_explicit_sysv_callbacks, run_independent_c
from mcp_e2e import TestSession, read_object, server, shutdown_suite_daemons
from src.spg_ordered_lowering import execute, lower
from src.spg_representation import FuelExhausted, RepresentationError, compile_program, observe
from tests.test_spg_representation import dispatch_program, replace_body

ROLES = ("find_transform", "run_transform", "pick", "relay", "ordered", "feedback", "feedback_impl")
TARGETS = {"pick": "find_transform", "relay": "run_transform", "feedback": "feedback_impl"}
TARGET = "linux-x86_64"


def digest(path):
    """Hash an immutable input artifact."""
    return sha256(path.read_bytes()).hexdigest()


def graph_rows(client, workspace, identities):
    """Collect exact function, required contract and native import edges through MCP resources."""
    uri = f"llmlang://workspace/{workspace}/object"
    rows = {}
    for role in ROLES:
        node = read_object(client, f"{uri}/functions/{identities[role]}")
        edges = sorted((row["relation"], row["uri"].split("/object/", 1)[1])
                       for row in node["outgoing"] if row["relation"] in {"Callee", "RequiredContract", "Import"})
        record = {"row": node["row"], "content_hash": node["content_hash"], "semantic_edges": edges}
        if role in TARGETS:
            symbol, = re.findall(r"callback_abi::([a-z_]+)\(", node["row"]["canonical_body"])
            assert symbol == TARGETS[role]
            callee = [edge for edge in edges if edge[0] == "Callee"]
            assert callee == [("Callee", f"functions/{identities[symbol]}")], (role, edges)
            expected_contract = node["row"]["provided_contract_hash"]
            assert ("RequiredContract", f"contracts/{expected_contract}") in edges, (role, edges)
        if role == "ordered":
            assert "c_invoke(callback," in node["row"]["canonical_body"]
            assert not edges, edges
            record["closure"] = "opaque_indirect_target"
        if role in ("find_transform", "run_transform"):
            foreign = node["row"]["canonical_body"]["foreign"]
            assert foreign["symbol"] == role
            assert edges == [("Import", f"imports/{foreign['import_hash']}")]
            record["import"] = read_object(client, f"{uri}/imports/{foreign['import_hash']}")["row"]
        rows[role] = record
    return rows


def foreign_projection(report, identities):
    """Match assumed verification boundaries to source roles and exact call tuples."""
    foreign = {row["implementation_hash"]: row for row in report["primitive_boundaries"] if row["primitive"] == "c_import"}
    projected = {}
    for caller in ("pick", "relay"):
        role = TARGETS[caller]
        boundary = foreign[identities[role]]
        declaration = boundary["primitive_contract"]["declaration"]
        assert boundary["status"] == "ASSUMED" and declaration["symbol"] == role and declaration["abi"] == "linux-x86_64-sysv"
        call, = boundary["calls"]
        assert (call["caller_impl_hash"], call["callee_impl_hash"]) == (identities[caller], identities[role])
        projected[role] = {"declaration": declaration, "verification_call": call, "assumption": boundary["primitive_contract_hash"]}
    indirect, = [row for row in report["primitive_boundaries"] if row["implementation_hash"] == identities["ordered"]]
    assert indirect["primitive"] == "unsafe_source" and indirect["status"] == "ASSUMED"
    assert not indirect["calls"] and "indirect calls" in indirect["primitive_contract"]["correspondence"]
    projected["ordered"] = {"assumption": indirect["primitive_contract_hash"],
                            "scope": indirect["primitive_contract"]["correspondence"]}
    return projected


def external(binary, root):
    """Replay real external callbacks and repeat the graph and native controls after cold import."""
    original = TestSession.call
    result = {}
    author_workspace = None

    def capture(client, name, args, **options):
        nonlocal author_workspace
        response = original(client, name, args, **options)
        if name == "apply_change_set" and args.get("idempotency_key") == "callbacks":
            author_workspace = response["workspace_id"]
            result["identities"] = {role: response["identities"][role] for role in ROLES}
            result["rows"] = graph_rows(client, response["workspace_id"], result["identities"])
        if name == "verify_workspace":
            result["proof"] = foreign_projection(response["report"]["report"], result["identities"])
        if name == "commit_workspace" and args["workspace_id"] == author_workspace:
            result["package_path"] = response["package_path"]
        return response

    (root / "author").mkdir()
    with patch.object(TestSession, "call", capture):
        check_c_callbacks(binary, root / "author")
    shutdown_suite_daemons()
    archive = root / "author" / "libindependent_callbacks.a"
    if not archive.is_file():
        archive, = (root / "author").rglob("libindependent_callbacks.a")
    fresh = root / "consumer"
    with server(binary, fresh, state_store="sqlite") as client:
        committed = client.call("import_package", {"path": result.pop("package_path")})
        opened = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        assert result["rows"] == graph_rows(client, opened["workspace_id"], result["identities"])
        report = client.call("verify_workspace", {"workspace_id": opened["workspace_id"],
                                                 "expected_revision": opened["revision"]})["report"]["report"]
        assert result["proof"] == foreign_projection(report, result["identities"])
        client.install_archives(archive)
        for optimize in (False, True):
            output = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": TARGET,
                                                   "artifact_kind": "c_shared", "optimize": optimize})
            level = 3 if optimize else 0
            run_independent_c(fresh, output, level)
            check_explicit_sysv_callbacks(fresh, output, level)
    result["fresh_sqlite_graph_and_assumptions_agree"] = True
    result["compiled_c_callback_oracle"] = {"author_and_consumer": True, "optimizations": [0, 3]}
    result["archive_sha256"] = digest(archive)
    return result


def recursive():
    """Compare exact reachable recursive edges and bounded behavior before and after rebind."""
    code = '0 if n == 0 else op("provider", emit("step", n - 1))'
    base = replace_body(dispatch_program(), "primary", code)
    revision = replace(base, bindings={"provider": "alternate"})
    results = {}
    for label, source in (("before", base), ("after", revision)):
        graph = compile_program(source)
        def key(slot):
            return graph.snapshot.mapping[f"implementation:{slot}"]
        candidate = key("primary" if label == "before" else "alternate")
        for entry in ("late", "direct"):
            artifact = lower(graph, entry)
            initial = candidate if entry == "late" else key("primary")
            expected = {(key(entry), initial)}
            if initial == key("primary"):
                expected.add((initial, candidate))
            actual = {(caller, instruction[2]) for caller, fn in artifact.functions
                      for instruction in fn.code if instruction[0] == "call"}
            assert actual == expected, (label, entry, actual, expected)
            outcomes = []
            for n in range(4):
                for fuel in range(1, 7):
                    if label == "before":
                        required, expected_value, trace = n + 2, 0, ("step",) * n
                    elif entry == "late":
                        required, expected_value, trace = 2, n + 2, ("first", "last")
                    elif n == 0:
                        required, expected_value, trace = 2, 0, ()
                    else:
                        required, expected_value, trace = 3, n + 1, ("step", "first", "last")
                    for action in (lambda: observe(graph, entry, (n,), fuel=fuel),
                                   lambda: execute(artifact, (n,), fuel=fuel)):
                        try:
                            observed = action()
                        except FuelExhausted:
                            assert fuel < required, (label, entry, n, fuel)
                        else:
                            assert fuel >= required and observed == (expected_value, trace), (label, entry, n, fuel, observed)
                    outcomes.append({"input": n, "fuel": fuel,
                                     "observed": [expected_value, trace] if fuel >= required else "FuelExhausted"})
            results[f"{label}_{entry}"] = {"entry": key(entry), "artifact": artifact.identity,
                                           "edges": sorted(actual), "behavior": outcomes}

    assert results["before_direct"]["entry"] == results["after_direct"]["entry"]
    before_edges = {tuple(row) for row in results["before_direct"]["edges"]}
    after_edges = {tuple(row) for row in results["after_direct"]["edges"]}
    assert len(before_edges - after_edges) == len(after_edges - before_edges) == 1
    assert len(before_edges & after_edges) == 1
    try:
        lower(compile_program(replace_body(base, "other", 'pin("other", n)')), "other")
    except RepresentationError as error:
        assert "exact recursive groups" in str(error)
        results["exact_recursive_lowering"] = "unsupported"
    else:
        raise AssertionError("unsupported exact recursion was accepted")
    results["omitted_edge_control"] = sorted(after_edges - before_edges)
    results["stale_edge_control"] = sorted(before_edges - after_edges)
    return results


def main():
    """Keep real Toolchain external evidence separate from the typed recursive prototype."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-call-closure-") as path:
        try:
            foreign = external(args.server, Path(path))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"python": platform.python_version(), "server_sha256": digest(args.server),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path) for path in (
            Path(__file__), MCP / "c_callback_target.py", MCP / "c_import_target.py",
            SPG / "src/spg_ordered_lowering.py", SPG / "tests/test_spg_representation.py",
        )}, "native": foreign, "recursive_prototype": recursive()}, indent=2))


if __name__ == "__main__":
    main()
