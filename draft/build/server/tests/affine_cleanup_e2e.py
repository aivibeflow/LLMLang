"""Exercise selected cleanup effects through ordinary MCP admission and replay."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from blocking_offload_target import check_effect_reselection, check_coroutine_cleanup_blocking
from mcp_e2e import scope
from unified_duplicates_e2e import session


def exercise(binary, state, store):
    result = check_coroutine_cleanup_blocking(binary, state, store=store)
    assert len(result["refusals"]) == 22
    scheduling = result["scheduling"]
    ids = result["identities"]
    rows = scheduling["functions"]
    iterations = rows[ids["iterations"]]
    assert iterations["known_may_mask"] == 2 and iterations["unknown_mask"] == 9
    assert iterations["forbids"]["coroutine_wait"]["status"] == "satisfied"
    assert iterations["forbids"]["coroutine_switch"] == {"status": "disallowed", "mask": 2}
    assert iterations["forbids"]["thread_switch"] == {"status": "unresolved", "mask": 8}
    assert [p for label, p in iterations["inline"] if label.startswith("cleanup ")] == [ids["ordinary_dispose"]]
    assert rows[ids["ordinary_dispose"]]["inline"] == [["cleanup_effects::release_value", ids["release_value"]]]
    assert rows[ids["named_discard"]]["known_may_mask"] == 17
    assert rows[ids["named_discard"]]["local_masks"] == [0, 0]
    assert rows[ids["move_out"]]["inline"] == []
    assert rows[ids["offloaded"]]["offloaded"] == [["cleanup_effects::exclusive_discard", ids["exclusive_discard"]]]
    assert rows[ids["offloaded"]]["known_may_mask"] == 6
    report = result["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and not report["checks"]
    for boundary in report["primitive_boundaries"]:
        assert boundary["status"] == "ASSUMED"
        assert boundary["target"] == {"arch": "x86_64", "os": "linux"}
        assert boundary["primitive_runtime_digest"] and boundary["primitive_contract_hash"]
        for edge in boundary["calls"]:
            assert edge["caller_impl_hash"] in result["identities"].values()
            assert edge["callee_impl_hash"] == boundary["implementation_hash"]
            assert edge["caller_required_contract_hash"] == boundary["contract_hash"]
            assert edge["obligation_hash"] and edge["verification_context_hash"]
    with session(binary, state, store) as client:
        selected = {"snapshot_id": result["snapshot"]}
        reopened = client.call("open_workspace", selected)
        for _ in range(2):
            response = client.call("verify_workspace", scope(reopened))
            assert response["scheduling_projection"] == scheduling
            replay = response["report"]
            assert replay["ok"] and replay["report"] == report
        result["rebound"] = check_effect_reselection(client, reopened, ids, scheduling, cleanup=True)
        request = {**selected, "target": "linux-x86_64"}
        for optimize in (False, True):
            built = client.call("build_package", {**request, "optimize": optimize})
            assert built["snapshot_id"] == result["snapshot"] and built["verification_status"] == "unchecked"
            subprocess.run([built["artifact"]], timeout=15, check=True)
        wrong = client.call("build_package", {**selected, "target": "linux-i686"}, succeeds=False)
        assert wrong["code"] == "UnsupportedProfile", wrong
        result.update(wrong_target=wrong, native="unchecked", exit_status=[0, 0])
    print(store, result["snapshot"], report["status"], len(report["primitive_boundaries"]), flush=True)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        results = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                   for store in ("file", "sqlite")}
        for field in ("snapshot", "report", "refusals", "identities", "scheduling", "rebound"):
            assert results["file"][field] == results["sqlite"][field], field
        if args.evidence:
            args.evidence.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
