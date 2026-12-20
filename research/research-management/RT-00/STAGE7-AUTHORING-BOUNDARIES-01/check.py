"""Check three Stage 7 evidence routes and one read-only maintained tool catalog."""

import argparse
from datetime import datetime, timezone
from hashlib import file_digest, sha1, sha256
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PIN = "4f0908b796ada99484305135f31e53498825a714"
CLEAN = "research/language-design/RT-01/CLEAN-WORKFLOW-01"
VALIDATION = "research/security/RT-16/INDEPENDENT-VALIDATION-01"
COLLAB = "research/toolchain-and-collaboration/RT-24/ISOLATED-COLLABORATION-01"
SERVER_SRC = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = "draft/build/server/tests"
INPUTS = {}


def git(*args):
    """Read the named source tree or its history."""
    return subprocess.check_output(["git", *args])


def read(path, revision=PIN):
    """Bind the input bytes to an exact ledger key."""
    raw = git("show", f"{revision}:{path}")
    INPUTS[f"{revision}:{path}"] = sha256(raw).hexdigest()
    return raw


def load(path):
    """Read one frozen JSON ledger."""
    return json.loads(read(path))


def digest(value):
    """Reconstruct the historical canonical JSON digest."""
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def authoring_review():
    """Classify the exact historical actions by source route and review scope."""
    archival = load(f"{CLEAN}/evidence.json")
    source = read(f"{CLEAN}/run.py").decode()
    assert sha256(source.encode()).hexdigest() == archival["runner_sha256"]
    assert archival["checkout_clean"]
    assert git("rev-parse", f"{archival['checkout']}^{{commit}}").decode().strip() == archival["checkout"]
    steps = [(row["operation"], row["status"]) for row in archival["operations"]]
    refusal = [pair for pair in steps if pair[1] in {"ValidationFailed", "REJECTED", "VerificationFailed"}]
    assert refusal == [("apply_change_set", "ValidationFailed"), ("verify_workspace", "REJECTED"),
                       ("commit_workspace", "VerificationFailed")]
    assert len(steps) == 13
    assert steps[-5:] == [("verify_workspace", "VERIFIED"), ("commit_workspace", "ok"),
                          ("reviewer_import_package", "ok"), ("reviewer_build_package", "ok"),
                          ("independent_native_observation", "equals-42")]
    assert archival["verification_witness"] == {"status": "confirmed-source", "observed": 41}
    assert re.search(r"imported\[\"snapshot_id\"\] == package\[\"snapshot_id\"\]", source)
    assert 'client.call("build_package", {"snapshot_id": imported["snapshot_id"]' in source
    assert "assert native(artifact) == EXPECTED" in source and "EXPECTED = 42" in source
    assert "record[\"subject\"] != record[\"verified_subject\"]" in source
    assert 'observed_health_result = 41' in source
    assert 'db.execute("SELECT route FROM active_route").fetchone() == ("baseline",)' in source
    assert "stage(database, candidate, \"baseline\", native(artifact) == EXPECTED)" in source
    operations = (
        ("baseline", False, True, "canary"),
        ("baseline", True, False, "canary"),
        ("baseline", True, True, "canary"),
        ("baseline", True, True, "canary"),
        ("canary", True, True, "baseline"),
    )
    route = "baseline"
    transitions = []
    for expected, identity, passed, requested in operations:
        accepted = route == expected and identity and passed
        after = requested if accepted else route
        transitions.append({"before": route, "after": after, "admitted": accepted})
        route = after
    stages = ("wrong_candidate_evidence", "failed_preflight", "matched_canary", "stale_activation")
    restored = archival["rollout"]
    assert [restored[name] for name in stages] == ["selected" if row["admitted"] else "refused" for row in transitions[:-1]]
    assert route == restored["reopened_route"] and restored["seeded_unhealthy_value"] == 41
    assert archival.keys().isdisjoint({"reviewed_elf_sha256", "reviewer_build_sha256"})
    return {"workflow_operations": len(steps), "deliberate_failures": refusal, "checkout": archival["checkout"],
            "persisted_snapshot": archival["snapshot"], "verified_native_result": 42, "rollback_transitions": transitions,
            "artifact_hash_archived_in_workflow_ledger": False, "health_after_activation": "synthetic-41",
            "historical_build_reexecuted_here": False}


def finite_gate():
    """Recompute all finite observations without running the historical security gate."""
    archival = load(f"{VALIDATION}/evidence.json")
    assert sha256(read(f"{VALIDATION}/run.py")).hexdigest() == archival["runner_sha256"]
    policy = read("research/security/PROTOTYPES/RT-16-AUTHORIZATION-01/policy.py", archival["baseline"])
    assert sha256(policy).hexdigest() == archival["policy_sha256"]
    recipe = archival["authorized_request"]
    assert recipe["domain"] == [0, 255]
    domain = list(range(256))
    kinds = recipe["checks"]
    assert kinds == ["arithmetic", "ordered_trace"]
    cases = {}
    count = 0
    for label, entry in archival["validation_cases"].items():
        candidate = entry["candidate"]
        budget = entry["authorized_budget"]
        rejected = {name: [] for name in kinds}
        produced = []
        for given in domain[:budget]:
            wanted, actual = (given + 1) & 255, given + 1
            if actual > 255:
                actual = 0 if candidate["increment"] == "wrap" else 255
            visible = [given, actual]
            if candidate["logging"] == "result-then-original":
                visible.reverse()
            if actual != wanted:
                rejected[kinds[0]].append(given)
            if visible != [given, wanted]:
                rejected[kinds[1]].append(given)
            produced.append([given, [actual, visible]])
        assert produced == entry["evaluated_rows"] and rejected == entry["counterexamples"]
        count += len(produced)
        expected = ["failed" if rejected[name] else "passed" if budget == 256 else "unknown" for name in kinds]
        reports = entry["engagements"]
        assert len(reports) == 2 and reports[0]["agent_claim"] != reports[1]["agent_claim"]
        assert reports[0]["evidence"] == reports[1]["evidence"]
        admitted = all(status == "passed" for status in expected)
        for report in reports:
            assert report["decision"]["allowed"] is admitted
            for observed, name, status in zip(report["evidence"], kinds, expected, strict=True):
                record = observed["record"]
                assert observed["digest"] == digest(record)
                assert record["context"]["candidate"] == digest(candidate)
                assert record["context"]["assumptions"] == digest({"domain": domain, "required_checks": kinds})
                assert record["context"]["target"] == "uint8-model"
                assert record["check_id"] == name and record["result"] == status
        cases[label] = {"candidate_scope": digest(candidate), "input_count": budget, "disposition": expected,
                        "counterexamples_per_check": {name: len(rejected[name]) for name in kinds},
                        "decision": admitted}
    controls = {name: entry["decision"] for name, entry in archival["evidence_controls"].items()}
    assert all(not row["allowed"] for row in controls.values())
    assert len(controls) == 5 and count == 1533
    return {"independent_byte_evaluations": count, "cases": cases, "archived_refusals": controls}


def git_id(kind, content):
    """Compute a Git object ID directly from its serialized bytes."""
    frame = f"{kind} {len(content)}\0".encode() + content
    return sha1(frame, usedforsecurity=False).hexdigest()


def tree_id(a, b):
    """Recreate the tiny fixed file tree without writing repository state."""
    content = b""
    entries = (("a", f"{a}\n"), ("b", f"{b}\n"), ("capacity", "4\n"), ("notes", "base\n"))
    for path, text in entries:
        content += f"100644 {path}\0".encode() + bytes.fromhex(git_id("blob", text.encode()))
    return git_id("tree", content)


def commit_id(tree, parent, actor, message):
    """Recreate a deterministic collaborator commit envelope."""
    stamp = int(datetime(2026, 11, 25, tzinfo=timezone.utc).timestamp())
    identity = f"{actor} <{actor}@example.invalid> {stamp} +0000"
    parent_line = f"parent {parent}\n" if parent else ""
    content = f"tree {tree}\n{parent_line}author {identity}\ncommitter {identity}\n\n{message}\n"
    return git_id("commit", content.encode())


def exact_review(case, parent, proposal, a, b):
    """Bind a recorded successful or capacity-rejected review to its exact tree and candidate."""
    assert case["base"] == parent and case["proposal"] == proposal
    assert case["tree"] == tree_id(a, b) and case["values"] == {"a": a, "b": b, "capacity": 4}
    assert case["reviewer"] == "reviewer"
    assert case["status"] == ("approved" if a + b <= 4 else "capacity-rejected")
    return case["tree"]


def collaboration():
    """Recompute proposal, reviewed-tree and publication identities without doing a push."""
    archival = load(f"{COLLAB}/evidence.json")
    assert sha256(read(f"{COLLAB}/run.py")).hexdigest() == archival["source_sha256"]
    baseline = commit_id(tree_id(0, 0), None, "fixture", "base")
    model = {"compatible": (2, 0, 2, 2, 2), "capacity_conflict": (3, 0, 3, 3, 1),
             "text_conflict": (3, 2, 0, 2, 0)}
    rows = {}
    for name, (left, right_a, right_b, final_a, final_b) in model.items():
        record = archival["cases"][name]
        author_a = commit_id(tree_id(left, 0), baseline, "author_a", "change a")
        author_b = commit_id(tree_id(right_a, right_b), baseline, "author_b", "change b")
        assert record["baseline"] == baseline and record["author_heads"] == [author_a, author_b]
        first_tree = exact_review(record["first_review"], baseline, author_a, left, 0)
        first_target = commit_id(first_tree, baseline, "publisher", "publish first")
        assert record["first"] == {"status": "recovered-exact", "head": first_target}
        former = record["prior_review"]
        original_tree = exact_review(former["decision"], baseline, author_b, right_a, right_b)
        former_target = commit_id(original_tree, baseline, "publisher", "publish previous-review")
        assert former["target"] == former_target != first_target
        assert former["attempt"] == {"status": "stale-review", "head": first_target}
        if name == "text_conflict":
            assert record["second_review"] == {"status": "text-conflict", "base": first_target, "proposal": author_b}
        else:
            exact_review(record["second_review"], first_target, author_b, left, right_b)
        amended = name != "compatible"
        review = record["amended_review"] if amended else record["second_review"]
        proposal = (commit_id(tree_id(final_a, final_b), first_target, "author_b",
                              "explicit amendment after review") if amended else author_b)
        reviewed = exact_review(review, first_target, proposal, final_a, final_b)
        operation = "recovery" if amended else "second"
        final = commit_id(reviewed, first_target, "publisher", f"publish {operation}")
        assert record["final"] == {"status": "published", "head": final}
        assert record["fresh_clone_values"] == [final_a, final_b]
        assert record["upstream_commit_count_including_baseline"] == 3
        assert record["recovery_steps"] == (4 if amended else 0)
        assert record["original_author_proposals_retained"]
        rows[name] = {"base": baseline, "first": first_target, "final": final,
                      "final_values": [final_a, final_b], "stale_review_target": former_target,
                      "second_review": record["second_review"]["status"], "amended": amended}
    return rows


def maintained_catalog(server_executable):
    """Check only read-only discovery on the exact ordinary local daemon."""
    with server_executable.open("rb") as handle:
        assert file_digest(handle, "sha256").hexdigest() == SERVER_SHA
    assert not git("diff", "--name-only", SERVER_SRC, PIN, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.lock")
    checkout = Path(git("rev-parse", "--show-toplevel").decode().strip())
    for relative in (f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        assert (checkout / relative).read_bytes() == read(relative)
    sys.path.insert(0, str(checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="llmlang-stage7-catalog-") as scratch:
        try:
            with server(server_executable, Path(scratch) / "read-only") as client:
                catalog = client.request("tools/list")["tools"]
        finally:
            shutdown_suite_daemons()
    schema = {row["name"]: row["inputSchema"] for row in catalog}
    assert len(schema) == len(catalog)
    expected = {"create_package", "apply_change_set", "verify_workspace", "commit_workspace",
                "import_package", "build_package"}
    assert expected <= schema.keys()
    assert "snapshot_id" in schema["build_package"]["properties"]
    assert not {"stage", "rollout", "deploy", "rollback", "publish_checked", "record_health"} & schema.keys()
    return {"server_sha256": SERVER_SHA, "server_source": SERVER_SRC, "tools": sorted(schema),
            "input_schema_sha256": {name: digest(row) for name, row in schema.items()},
            "archived_tool_operations_in_current_catalog": sorted(expected),
            "catalog_only": True}


def main():
    """Write the deterministic review ledger."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    result = {"authoring": authoring_review(), "validation": finite_gate(),
              "collaboration": collaboration(), "current_catalog": maintained_catalog(args.server.resolve())}
    print(json.dumps({"baseline": PIN, "python": platform.python_version(), "inputs": INPUTS, "results": result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
