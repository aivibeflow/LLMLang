"""Exercise selected cleanup effects through ordinary MCP admission and replay."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from blocking_offload_target import check_coroutine_cleanup_blocking
from mcp_e2e import scope
from unified_duplicates_e2e import session


def exercise(binary, state, store):
    result = check_coroutine_cleanup_blocking(binary, state, store=store)
    assert len(result["refusals"]) == 22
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
            replay = client.call("verify_workspace", scope(reopened))["report"]
            assert replay["ok"] and replay["report"] == report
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
        for field in ("snapshot", "report", "refusals", "identities"):
            assert results["file"][field] == results["sqlite"][field], field
        if args.evidence:
            args.evidence.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
