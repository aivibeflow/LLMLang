"""ADR-071 hosted pair selection and cold replay through the HTTP MCP server."""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from unified_duplicates_e2e import session
from atomic_builtins import publish
from pinned_heavy_loop_target import author
from resume_context_e2e import verify


def exercise(binary, root, store):
    with session(binary, root / "author", store) as client:
        builtin = publish(client.call, pinned_fiber=True)
        app = author(client, builtin, "budget", """{
            let mut remaining: U64 = 2_000_000u64;
            while remaining > 0u64 {
                remaining = remaining - 1u64;
            }
            19i64
        }""", cancel_while_parked=True)
        package = Path(app["package_path"])
        names = {r["interfaceHash"]: r["name"] for r in json.loads((package / "interfaces.json").read_text())}
        ids = {names[r["interfaceHash"]]: r["implHash"] for r in json.loads((package / "bindings.json").read_text())}
        selected = {"snapshot_id": app["snapshot_id"]}
        view, receipts = verify(client, client.call("open_workspace", selected))
        runner = "task_run_cancellable_fiber_pair_i64"
        receipt, = (r for r in receipts if r["primitive"] == "builtin__" + runner)
        assert receipt["status"] == "ASSUMED" and receipt["primitive_runtime_digest"]
        edge, = receipt["calls"]
        assert edge["caller_impl_hash"] == ids["main"]
        assert edge["callee_impl_hash"] == receipt["implementation_hash"]
        assert edge["caller_required_contract_hash"] == receipt["contract_hash"]
        assert edge["verification_context_hash"] and edge["obligation_hash"]
        main = view["functions"][ids["main"]]
        assert [f"builtin::{runner} fiber -> budget::countdown", ids["countdown"]] in main["submitted"]
        assert ids["countdown"] not in {child for _, child in main["inline"]}

    with session(binary, root / "restore", store) as client:
        for snapshot in (builtin, app):
            restored = client.call("import_package", {"path": snapshot["package_path"]})
            assert restored["snapshot_id"] == snapshot["snapshot_id"]
        opened = client.call("open_workspace", selected)
        assert verify(client, opened) == (view, receipts)
        base = {**selected, "target": "linux-x86_64", "pinned_heavy_loop": "budget.countdown"}
        for policy, quantum, reason in [
            ("fifo", 100_000, "fifo does not accept"),
            ("uniform", 0, "supports only"),
            ("fair-share", 150_000, "supports only"),
        ]:
            error = client.call("build_package", {**base, "pinned_heavy_policy": policy,
                                "pinned_heavy_quantum_ns": quantum}, succeeds=False)
            assert reason in error["message"], error
        for optimize in (False, True):
            for policy, quantum, expected in [("fifo", None, 1), ("uniform", 100_000, 0),
                                              ("fair-share", 200_000, 0)]:
                options = {} if quantum is None else {"pinned_heavy_quantum_ns": quantum}
                built = client.call("build_package", {**base, **options, "optimize": optimize,
                                    "pinned_heavy_policy": policy})
                assert built["verification_status"] == "unchecked"
                observed = subprocess.run([built["artifact"]], timeout=15).returncode
                assert observed == expected, (store, optimize, policy, observed)
                print(store, optimize, policy, observed, flush=True)
        assert verify(client, opened) == (view, receipts)
        return view, receipts


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        binary = Path(sys.argv[1]).resolve()
        results = [exercise(binary, Path(tmp) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]
