"""Inspect real budget and termination boundaries on the exact parsed cleanup package."""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
from shutil import copyfile, which
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "ac1434d2406977a774de23f6625cddfa1461dbd8"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
ORIGINAL = "research/language-design/RT-03/PARSED-OWNERSHIP-CLEANUP-01"
TESTS = "draft/build/server/tests"
SOURCES = (
    "draft/src/server/main.rs", "draft/src/server/lib.rs", "draft/src/server/boogie_verify.rs",
    "draft/src/server/verification_runs.rs", "draft/src/server/boogie_process.rs",
    "draft/build/server/atomic_builtins.py", "draft/build/server/mcp_client.py",
    f"{TESTS}/mcp_e2e.py", f"{TESTS}/associated_operations_target.py", f"{TESTS}/c_import_target.py",
    f"{TESTS}/mcp_test_daemon.py", f"{ORIGINAL}/check.py", f"{ORIGINAL}/observer.c",
    f"{ORIGINAL}/raw-37.json", f"{ORIGINAL}/raw-91.json",
)
RECORD = "owned_paths.Owner"
OWNER = f"Structure<{RECORD}>"


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def need(condition, message):
    if not condition:
        raise ValueError(message)


def author_exact(client, source, scratch, archive_reference):
    """Use the original package authoring route and independently check all bodies."""
    from associated_operations_target import borrow, function, publish_as
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, declaration, make_archive
    from mcp_e2e import apply_request, local, read_object

    signatures = {
        "event": "(operation: I32) -> I32",
        "dispose": f"safe (self: {borrow(OWNER, 'exclusive')}) -> Unit",
        "inner": f"(owner: {OWNER}, mode: I32) -> {OWNER}",
        "outer": f"(owner: {OWNER}, mode: I32) -> {OWNER}",
        "inner_error": f"(owner: {OWNER}) -> I32",
        "outer_error": f"(owner: {OWNER}) -> I32",
        "worker": "async () -> I64",
        "cancel": "() -> Bool",
        "budget": "() -> Bool",
        "run_case": "(mode: I32) -> Bool",
        "main": "() -> ExitStatus",
    }
    archive = make_archive(scratch, "ordinary_owned_paths_probe", (source / "observer.c").read_text(), "-O2")
    need(digest(archive) == archive_reference["observer_archive_sha256"], "archived C metadata differs")
    builtin = publish(client.call, host_threads=True, movable_scope=True, key="ordinary-owned-paths")
    workspace = client.call("create_package", {"name": "owned_paths", "language_version": EDITION})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "put_structure", "id": "owner", "name": RECORD, "parents": [],
         "fields": [{"name": "tag", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": RECORD, "structure": local("owner"), "expected_structure": None},
        declaration("event_c", "record_cleanup_case", archive), *binding("event_c", target=True),
    ]
    bodies = {}
    for name, signature in signatures.items():
        body = json.loads((source / f"{name}.body.json").read_bytes())["canonicalBody"]
        bodies[name] = body
        operations.extend([function(name, signature, body), *publish_as(name, f"{RECORD}.dispose" if name == "dispose" else None)])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "casework", operations))
    ids = edited["identities"]
    authored = {}
    for name, body in bodies.items():
        uri = f"llmlang://workspace/{edited['workspace_id']}/object/functions/{ids[name]}"
        row = read_object(client, uri)["row"]
        authored[name] = {"implementation": ids[name], "template_sha256": sha256(body.encode()).hexdigest(),
                          "stored_body_sha256": sha256(row["canonical_body"].encode()).hexdigest()}
    need(authored == archive_reference["stored_bodies"], "source identities differ from archived original")
    return edited, authored, bodies["budget"]


def receipt(client, workspace):
    """Read exact reported cases and attempt records through ordinary MCP."""
    from mcp_e2e import read_object, scope

    preview = client.call("verify_workspace", scope(workspace))
    report = preview["report"]["report"]
    observed = []
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    for run in preview["run_ids"]:
        row = read_object(client, f"{uri}/verification_runs/{run}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{row['obligation_hash']}")["row"]
        observed.append({"status": row["status"], "obligation": obligation})
    return {"status": report["status"], "ok": preview["report"]["ok"], "scalar_status": report.get("scalar_status"),
            "wire_sha256": report.get("boogie_source_sha256"), "timeout_seconds": report.get("timeout_seconds"),
            "checks": report["checks"], "identities": report.get("identities", {}),
            "attempts": sorted(observed, key=lambda row: row["obligation"]["obligation_hash"]),
            "no_behavioral_obligations": sorted(report.get("no_behavioral_obligations", [])),
            "primitive_boundaries": report.get("primitive_boundaries", []), "unsupported": report.get("unsupported", [])}


def revise_budget(client, initial, ids, old_body, archive):
    from associated_operations_target import function
    from mcp_e2e import apply_request, local, read_object

    reopened = client.call("open_workspace", {"snapshot_id": initial})
    changed = client.call("apply_change_set", apply_request(
        reopened["workspace_id"], reopened["revision"], "adjust-budget", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            function("budget_v2", "() -> Bool", old_body.replace("fuel = 2i32", "fuel = 3i32"), ids["plain"]),
            {"op": "bind", "interface": ids["budget_api"], "implementation": local("budget_v2"),
             "expected_implementation": ids["budget"]},
        ],
    ))
    identity = changed["identities"]["budget_v2"]
    uri = f"llmlang://workspace/{changed['workspace_id']}/object/functions/{identity}"
    actual = {"implementation": identity, "canonical_body": read_object(client, uri)["row"]["canonical_body"]}
    need(actual == archive["revised_budget"], "archived revised budget source changed")
    return changed, actual


def add_scalar_control(client, snapshot):
    """Author one uncalled and separate provable scalar function."""
    from associated_operations_target import function, publish_as
    from mcp_e2e import apply_request, local

    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    body = json.loads((HERE / "scalar-control.body.json").read_bytes())["canonicalBody"]
    operations = [
        {"op": "set_version", "version": "3", "expected_version": "1"},
        {"op": "put_contract", "id": "scalar_contract", "rules": [
            {"kind": "requires", "predicate": "0 <= n <= 3"},
            {"kind": "ensures", "predicate": "result == n + 1"},
        ]},
        function("scalar_control", "(n: I64) -> I64", body, local("scalar_contract")),
        *publish_as("scalar_control", contract=local("scalar_contract")),
    ]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                        "scalar-control", operations))


def run_cap(server_binary, source, cap, archive, plan, saved):
    from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons

    with TemporaryDirectory(prefix=f"llmlang-cleanup-budget-{cap}-") as path:
        scratch = Path(path)
        capture = scratch / "capture"
        capture.mkdir()
        env = {"BOOGIE": str(HERE / "budget-boogie.sh"), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
               "LLMLANG_BOOGIE_RESOURCE_CAP": str(cap), "LLMLANG_BUDGET_CAPTURE": str(capture), "TMPDIR": str(scratch)}
        try:
            with patch.dict(os.environ, env), server(server_binary, scratch / "catalog") as client:
                edited, authored, old_body = author_exact(client, source, scratch, archive)
                schema, = [tool["inputSchema"] for tool in client.request("tools/list")["tools"]
                           if tool["name"] == "verify_workspace"]
                need(plan["candidate_budget_field"] not in schema["properties"], "recognized termination limit was found")
                baseline = receipt(client, edited)
                refusals = {}
                for candidate in plan["budget_limits"]:
                    request = {**scope(edited), plan["candidate_budget_field"]: candidate}
                    refused = client.call("verify_workspace", request, succeeds=False)
                    need(plan["candidate_budget_field"] in refused["message"], f"wrong limit refusal: {refused}")
                    refusals[str(candidate)] = refused
                rank = client.call("apply_change_set", apply_request(
                    edited["workspace_id"], edited["revision"], "decrease-probe", [
                        {"op": "put_contract", "id": "termination_rank",
                         "rules": [{"kind": "decreases", "predicate": "3"}]},
                    ],
                ), succeeds=False)
                need("decreases" in rank["message"], f"wrong rank refusal: {rank}")
                committed = client.call("commit_workspace", scope(edited))
                revised, revised_source = revise_budget(client, committed["snapshot_id"], edited["identities"], old_body, archive)
                updated = receipt(client, revised)
                for untouched in (baseline, updated):
                    attempt, = untouched["attempts"]
                    need(untouched["status"] == "ASSUMPTIONS_RECORDED" and untouched["ok"] and not untouched["checks"]
                         and untouched["wire_sha256"] is None and untouched["timeout_seconds"] is None and
                         attempt["status"] == "ASSUMED" and
                         attempt["obligation"]["caller_impl_hash"] == edited["identities"]["event_c"],
                         f"real proof-job boundary changed: {untouched}")
                need(not list(capture.glob("*.bpl")), "original source unexpectedly scheduled Boogie")
                control = add_scalar_control(client, committed["snapshot_id"])
                proof = receipt(client, control)
                identity = control["identities"]["scalar_control"]
                need(set(value["implementation_hash"] for value in proof["identities"].values()) == {identity},
                     f"control verifier checked unexpected body: {proof}")
                wire = capture / f"{proof['wire_sha256']}.bpl"
                need(digest(wire) == proof["wire_sha256"], "captured solver input differs from reported identity")
                prefix = wire.with_suffix("")
                flags = prefix.with_suffix(".args").read_text().splitlines()
                need(flags[-1] == f"/rlimit:{cap}", "tool did not receive the declared resource cap")
                output = prefix.with_suffix(".stdout").read_text()
                errors = prefix.with_suffix(".stderr").read_text()
                summary = [line.strip() for line in (output + "\n" + errors).splitlines()
                           if re.search(r"resource|inconclusive|timed out|finished with", line, flags=re.I)]
                tool_status = int(prefix.with_suffix(".status").read_text())
                low = cap == min(plan["budget_limits"])
                expected = "UNKNOWN" if low else "PARTIALLY_VERIFIED"
                need(proof["status"] == expected and proof["ok"] != low and tool_status == 0,
                     f"unexpected real capped prover disposition: {proof}; {output!r}, {errors!r}")
                control_attempts = [item for item in proof["attempts"]
                                    if item["obligation"].get("caller_impl_hash") == identity]
                expected_attempts = {kind: "UNKNOWN" if low else "VERIFIED"
                                     for kind in ("body_conformance", "public_refinement")}
                need({row["obligation"]["kind"]: row["status"] for row in control_attempts} == expected_attempts and
                     len(control_attempts) == 2 and proof["timeout_seconds"] == 30,
                     f"resource cut-off did not preserve exact attempt scopes: {control_attempts}")
                if low:
                    need(any(re.search("resource", line, re.I) for line in summary) and
                         not any(re.search("timed out", line, re.I) for line in summary),
                         f"missing exhausted-resource diagnostic: {summary}")
                final = client.call("commit_workspace", scope(control), succeeds=not low)
                need(not low or final["code"] == "VerificationFailed", f"exhausted control did not refuse: {final}")
                if saved is not None:
                    copyfile(wire, saved / f"cap-{cap}.bpl")
                return {"budget": cap, "schema": schema, "rejected_budget_field": refusals,
                        "rejected_rank": rank, "source_identities": authored, "revised_source": revised_source,
                        "original": baseline, "revised": updated, "control_identity": identity, "control": proof,
                        "real_prover": {"flag": flags[-1], "summary": summary, "exit_status": tool_status},
                        "control_commit": "published" if not low else final["code"],
                        "sampled_scratch_bytes": sum(file.stat().st_size for file in scratch.rglob("*") if file.is_file())}
        finally:
            shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    root = args.checkout
    source = root / ORIGINAL
    files = SOURCES + tuple(str(path.relative_to(root)) for path in sorted(source.glob("*.body.json")))
    need(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *files]),
         "checked maintained inputs differ from the preregistered baseline")
    build_inputs = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    need(digest(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build_inputs]),
        "prepared server or checked archived build inputs differ")
    if args.captured is not None:
        args.captured.mkdir()
    plan = json.loads((HERE / "preregister.json").read_bytes())
    archive = json.loads((source / "raw-37.json").read_bytes())
    second = json.loads((source / "raw-91.json").read_bytes())
    for key in ("stored_bodies", "revised_budget", "observer_archive_sha256"):
        need(archive[key] == second[key], "published exact source authority differs between original runs")
    sys.path.insert(0, str(root / TESTS))
    observations = [run_cap(args.server, source, cap, archive, plan, args.captured) for cap in plan["budget_limits"]]
    low, high = observations
    need(low["control"]["wire_sha256"] == high["control"]["wire_sha256"]
         and low["control_identity"] == high["control_identity"], "resource control changed the checked subject")
    print(json.dumps({"baseline": BASELINE, "prepared_server_source": SERVER_SOURCE,
                      "host": platform.uname()._asdict(), "python": platform.python_version(),
                      "hash_seed": os.environ.get("PYTHONHASHSEED"),
                      "tool_sha256": {name: digest(Path(path)) for name, path in {
                          "server": args.server, "boogie": os.environ["BOOGIE"], "z3": os.environ["Z3"],
                          "cc": which("cc"), "ar": which("ar"), "dotnet": Path(os.environ["DOTNET_ROOT"]) / "dotnet",
                          "wrapper": HERE / "budget-boogie.sh",
                      }.items()},
                      "sources": {name: digest(root / name) for name in files}, "observations": observations},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
