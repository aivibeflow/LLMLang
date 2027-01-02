"""Re-derive the RT-19 c3 evidence boundary from exact prior and new receipts."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

from run import BASE, ROOT

HERE = Path(__file__).resolve().parent
JOINT_SHA256 = "95fe544a16419d0a2535d5d832fbadeea27ff45618d46e8c982ad7e758c7d584"
CASES = {"json/http", "json/mcp-stdio", "sqlite/http", "sqlite/mcp-stdio"}


def pin(checkout, path):
    """Read the exact Git input, even when a concurrent agent updates its working copy."""
    return subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])


def read(path):
    """Read either the archived compression or a newly reproduced plain receipt."""
    raw = path.read_bytes()
    return json.loads(gzip.decompress(raw) if path.suffix == ".gz" else raw)


def older(checkout, joint):
    """Compare earlier publication cuts, retry cuts and ordinary Git evidence independently."""
    registered = {
        "r8": ROOT / "PERSISTENT-MCP-WORKSPACE-RECOVERY-01/evidence.json",
        "r10": ROOT / "APPLY-RECEIPT-RECOVERY-01/evidence.json",
        "r12": ROOT / "TRACKED-IMPORT-RESTART-01/audit.json",
    }
    raws = {name: pin(checkout, path) for name, path in registered.items()}
    values = {name: json.loads(raw) for name, raw in raws.items()}
    old = values["r8"]
    assert old["actual_daemon_exits"] == 8
    assert old["already_published_exact_recoveries"] == old["staged_early_attempts_discarded"] == 4
    assert old["shared_stable_observations"]["permissions"] == {
        "endpoint_mode": "0600", "unauthenticated_http_after": 401, "unauthenticated_http_before": 401}
    retry = values["r10"]["cases"]
    assert len(retry) == 8 and len({case["checkpoint"] for case in retry}) == 2
    assert all(row["same_key_other_payload"]["code"] == "Conflict"
               and row["same_key_sibling_unaffected"] and row["transport_reply_lost_at_cut"] for row in retry)
    tracked = values["r12"]["counts"]
    assert (tracked["route_fixture_sequences"], tracked["git_to_spg_matches"], tracked["workspace_retention_matches"]) == (4, 16, 8)
    compressed = joint.read_bytes()
    assert sha256(compressed).hexdigest() == JOINT_SHA256
    tested = [cell for fixture in json.loads(gzip.decompress(compressed))["fixtures"].values() for cell in fixture["cells"]]
    assert len(tested) == 64
    assert all(cell["semantics"]["stale"]["code"] == "StaleRevision" for cell in tested)
    assert all(cell["catalog"]["initial"]["content_sha256"] == cell["catalog"]["restart"]["content_sha256"]
               and not cell["catalog"]["initial"]["pending_record"] for cell in tested)
    statuses = Counter(row["status"] for cell in tested for role in cell["authority"].values() for row in role.values())
    assert statuses == {401: 384}
    assert sum(cell["action"]["exit"] == 74 and cell["action"]["reply_bytes"] == 0 for cell in tested) == 32
    assert sum(cell["daemon_stop"] == -9 for cell in tested) == 32
    return {
        "r8": {"actual_publication_cuts_per_replay": 8, "exact_after_publication": 4,
               "staged_only_discarded": 4, "permissions": old["shared_stable_observations"]["permissions"]},
        "r10": {"same_authority_edit_cuts": len(retry), "changed_payload_refused": len(retry)},
        "r12": tracked,
        "r14": {"independent_matrix_cases": len(tested), "one_bearer_context_http_401s": statuses[401],
                "ref_cuts_with_no_reply": 32, "idle_native_daemon_kills": 32},
        "artifact_sha256": {**{name: sha256(raw).hexdigest() for name, raw in raws.items()}, "r14": JOINT_SHA256},
    }


def boundary(checkout, tools):
    """Verify the normal bearer and server-side authority boundaries against source."""
    http = pin(checkout, "draft/src/server/http.rs").decode()
    core = pin(checkout, "draft/src/server/lib.rs").decode()
    entry = pin(checkout, "draft/src/server/main.rs").decode()
    handler = http[http.index("async fn handle("):http.index("fn authorized(")]
    scoped = http[http.index("async fn inspect_spg("):]
    assert "!authorized(&headers, &state.token_digest)" in handler
    assert "spg_cookie.accepts(headers)" in scoped and 'server.call("inspect_spg", input)' in scoped
    assert '.route("/mcp", any(handle))' in http and '.route("/spg/api", post(inspect_spg))' in http
    assert "principal_uid: metadata.uid()" in core and "principal_uid: self.principal_uid" in core
    retry = core[core.index("fn apply(&mut self, args: ChangeInput)"):core.index("apply_change_set/clone candidate")]
    assert "receipt.digest == request" in retry and "principal_uid" not in retry
    assert 'record(&[("path", string())], &[], false)' in entry
    assert set(re.findall(r'tool\(\s*"([a-z_]+)"', entry)) <= set(tools)
    assert not any(re.search(r"git|worktree|repository|grant|principal", tool) for tool in tools)
    return {
        "ordinary_advertised_tools": tools,
        "mcp_auth_context": "single configured bearer",
        "observer_context": "issued local cookie dedicated to inspect_spg",
        "receipt_provenance": "state directory owner UID, not a request identity",
        "ordinary_git_publication_tool": False,
        "ordinary_per_workspace_non_owner_authorization": False,
    }


def exercise(raw):
    """Count matching denied/allowed permission outcomes and exact workspace projections."""
    rows = raw["routes"]
    assert raw["baseline"] == BASE and set(rows) == CASES
    old, new = (raw["git"][key] for key in ("old", "fresh"))
    assert old["head"] != new["head"] and old["tree"] != new["tree"] and len(old["files"]) == len(new["files"]) == 94
    assert not old["status"] and not new["status"]
    result = Counter()
    for row in rows.values():
        denied = row["state_directory_refusal"]
        assert denied == {"original_mode": "0700", "refused_mode": "0750", "exit": 1, "endpoint": False,
                          "expected_diagnostic": "llmlang-server: AccessDenied: state directory must be private to its owner",
                          "store_file_digest_identical": True}
        assert row["state_directory_restored"] == "0700" and row["endpoint_modes"] == ["0600", "0600"]
        for phase in ("initial_observer", "reopened_observer"):
            observer = row[phase]
            assert observer == {"owner_observer_status": 200, "cookie_read_status": 200, "cookie_mutation_status": 401,
                                "cookie_path": "/spg/api", "cookie_secure": True, "cookie_http_only": True,
                                "cookie_same_site": "Strict", "same_spg_view": True}
            result["observer_reads"] += 1
            result["cookie_only_mcp_mutations_refused"] += 1
        assert row["revoked_bearer_status"] == row["retired_observer_status"] == 401
        assert row["new_owner_replayed_same_receipt"] and row["receipt_matches_directory_owner"]
        assert row["no_catalog_change_under_denial_or_exact_retry"]
        assert row["stale"] == {"code": "StaleRevision", "message": "current revision is 1"}
        assert row["git_old"] == old["head"] and row["git_fresh"] == new["head"]
        assert row["initial_workspaces"] == row["retained_workspaces"]
        assert [row["initial_workspaces"][name]["revision"] for name in ("edited", "sibling")] == [1, 0]
        assert [row["initial_workspaces"][name]["spg"]["manifest"]["dependencies"] for name in ("edited", "sibling")] == [
            {"dependency": "1.0.0"}, {"dependency": "1.0.0"}]
        result.update(("paired_routes", "unsafe_directory_starts_refused", "retired_bearers_refused",
                       "retired_observers_refused", "exact_owner_retries", "stale_edits_refused"))
    reference = rows["json/http"]
    assert all(row == reference for row in rows.values())
    return result, reference


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--preliminary", type=Path, default=HERE / "replay-37.json.gz")
    parser.add_argument("--replay", type=Path, default=HERE / "replay-91.json.gz")
    parser.add_argument("--joint", type=Path, default=HERE.parent / "TRACKED-JOINT-SYNC-01/replay-37.json.gz")
    args = parser.parse_args()
    result, final = exercise(read(args.replay))
    pilot_result, preliminary = exercise(read(args.preliminary))
    assert result == pilot_result
    for field in ("initial_observer", "reopened_observer", "state_directory_refusal", "stale",
                  "new_owner_replayed_same_receipt", "receipt_matches_directory_owner"):
        assert preliminary[field] == final[field]
    print(json.dumps({"prior": older(args.checkout, args.joint), "local_context_controls": result,
                      "source_boundary": boundary(args.checkout, final["advertised_tools"]),
                      "criterion": "open for ordinary per-principal and coordinated Git publication evidence"},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
